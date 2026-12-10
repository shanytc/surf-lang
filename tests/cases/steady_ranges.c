/* Int variables whose every value stays in one range (see steady_ranges.sf) */
#include <stdio.h>

static int max(int a, int b) { return a > b ? a : b; }
static int min(int a, int b) { return a < b ? a : b; }


int a[64];
int moves = 0;

int checksum(int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s = (s * 31 + a[i]) % 1000003;
    return s;
}

void comb(int n) {
    int gap = n;
    int swapped = 1;
    while (gap > 1 || swapped) {
        gap = max(gap * 10 / 13, 1);
        swapped = 0;
        int stop = n - gap;
        for (int i = 0; i < stop; i++) {
            if (a[i] > a[i + gap]) {
                int t = a[i];
                a[i] = a[i + gap];
                a[i + gap] = t;
                moves++;
                swapped = 1;
            }
        }
    }
}

int main(void) {
    for (int i = 0; i < 64; i++) a[i] = (i * 37 + 11) % 61 - 20;
    comb(50);
    printf("%d %d %d %d\n", moves, a[0], a[49], checksum(64));
    // (a variable going down through negative numbers: indexes from it keep their sign)
    int k = -3;
    int sum = 0;
    for (int r = 0; r < 4; r++) {
        k = min(k * 2 / 3, -1);
        for (int i = 3; i < 20; i++) sum += a[i + k] * (r + 1);
    }
    printf("%d %d\n", k, sum);
    // (div of negative numbers rounds toward 0; max and min at their ends)
    int d = -7;
    int e = 7;
    int f = 0;
    for (int r = 0; r < 3; r++) {
        d = d / 2;
        e = max(min(e * 3 / 2, 20), -20);
        f = f + a[e + 20] + a[d + 10];
    }
    printf("%d %d %d\n", d, e, f);
    // (a limit worked out before its loop, from variables the loop doesn't change)
    int lo = 5;
    int width = 3;
    for (int r = 0; r < 5; r++) {
        width = max(width * 3 / 2, 2);
        int limit = 60 - width;
        int s = 0;
        for (int i = lo; i < limit; i++) s += a[i + width] - a[i];
        printf("%d %d\n", width, s);
    }
    // (a value that can't be bounded: indexes from it are made as always)
    int w = a[7];
    for (int r = 0; r < 3; r++) {
        w = w * 3 + a[r];
        printf("%d\n", a[(w % 50 + 50) % 50]);
    }
    return 0;
}
