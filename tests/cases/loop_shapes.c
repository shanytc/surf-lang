/* Loops made without the jumps a processor guesses wrong, or with fewer instructions (see
 * loop_shapes.sf) */
#include <stdio.h>
#include <stdlib.h>

unsigned seed = 777;
static int next(int n) {
    seed = seed * 1103515245u + 12345u;
    return (int)((seed >> 16) % (unsigned)n);
}

/* a[lo..hi) sorted: each merge takes the smaller of two first values */
static void merge_part(int *a, int *spare, int lo, int hi) {
    if (hi - lo < 2) return;
    int mid = lo + (hi - lo) / 2;
    merge_part(a, spare, lo, mid);
    merge_part(a, spare, mid, hi);
    int *left = a + lo, *right = a + mid, *out = spare + lo;
    while (left < a + mid && right < a + hi) {
        if (*right < *left) {
            *out = *right;
            right++;
        } else {
            *out = *left;
            left++;
        }
        out++;
    }
    while (left < a + mid) {
        *out = *left;
        left++;
        out++;
    }
    while (right < a + hi) {
        *out = *right;
        right++;
        out++;
    }
    for (int k = lo; k < hi; k++) a[k] = spare[k];
}

/* bytes merged by index, the larger first, counting the moves either way */
static int merge_bytes(const unsigned char *x, int nx, const unsigned char *y, int ny, unsigned char *out) {
    int i = 0, j = 0, o = 0, fromx = 0, fromy = 0;
    while (i < nx && j < ny) {
        if (x[i] >= y[j]) {
            out[o] = x[i];
            i += 1;
            fromx += 3;
        } else {
            out[o] = y[j];
            j += 1;
            fromy -= 2;
        }
        o++;
    }
    return i * 1000 + j * 100 + fromx + fromy + o;
}

/* Collatz chains, from negative starts too: halving an even number is a shift either way */
static int chains(int from, int to) {
    int total = 0, longest = 0;
    for (int start = from; start < to; start++) {
        int n = start, steps = 0;
        while (n != 1 && n != -1 && n != -5 && n != -17 && n != 0 && steps < 500) {
            if (n % 2 == 0) n = n / 2;
            else n = 3 * n + 1;
            steps++;
        }
        total += steps;
        if (steps > longest) longest = steps;
    }
    return total * 1000 + longest;
}

/* a sieve: the inner loop steps by the prime */
static int sieve(unsigned char *composite, int n) {
    for (int i = 0; i < n; i++) composite[i] = 0;
    int count = 0, last = 0;
    for (int i = 2; i < n; i++) {
        if (composite[i]) continue;
        count++;
        last = i;
        for (int j = i + i; j < n; j += i) composite[j] = 1;
    }
    return count * 100000 + last;
}

/* counters from below 0, indexing a pointer into the middle of an array */
static int around(const int *middle, int lo, int hi) {
    int s = 0;
    for (int k = lo; k < hi; k++) s = s * 3 + middle[k];
    for (int k = hi - 1; k >= lo; k -= 2) s = s * 5 - middle[k];
    for (int k = lo; k <= hi - 3; k += 3) s += middle[k] * k;
    return s;
}

/* rounds mostly cut short */
static int skipping(const int *a, int n) {
    int kept = 0, sum = 0;
    for (int i = 0; i < n; i++) {
        if (a[i] % 7 != 0) continue;
        kept++;
        sum += a[i];
    }
    return kept * 10000 + sum;
}

int main(void) {
    int n = 300;
    int *a = malloc(n * sizeof(int));
    int *spare = malloc(n * sizeof(int));
    for (int i = 0; i < n; i++) a[i] = next(40) - 20;
    merge_part(a, spare, 0, n);
    int check = 0;
    for (int i = 0; i < n; i++) check = check * 31 + a[i];
    printf("%d %d %d %d\n", a[0], a[n / 2], a[n - 1], check);
    unsigned char x[50], y[37], out[87] = {0}; /* Surf clears an array it declares */
    for (int i = 0; i < 50; i++) x[i] = 250 - i * 5;
    for (int i = 0; i < 37; i++) y[i] = 200 - i * 3;
    int merged = merge_bytes(x, 50, y, 37, out);
    int sum = 0;
    for (int i = 0; i < 87; i++) sum = sum * 7 + out[i];
    printf("%d %d\n", merged, sum);
    printf("%d %d\n", chains(1, 3000), chains(-300, 40));
    unsigned char *composite = malloc(5000);
    printf("%d %d\n", sieve(composite, 5000), sieve(composite, 3));
    int b[101];
    for (int i = 0; i < 101; i++) b[i] = next(1000) - 500;
    printf("%d %d %d\n", around(b + 50, -50, 51), around(b + 50, -7, -2), around(b + 50, 3, 3));
    printf("%d\n", skipping(b, 101));
    free(composite);
    free(spare);
    free(a);
    return 0;
}
