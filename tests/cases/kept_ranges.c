/* Variables a loop keeps in a range: remainders of what can't be negative (see kept_ranges.sf) */
#include <stdio.h>

unsigned seed = 4321;
static int next(int n) {
    seed = seed * 1103515245u + 12345u;
    return (int)((seed >> 16) % (unsigned)n);
}

/* a hash of bytes: never negative */
static int hash_bytes(const unsigned char *b, int n) {
    int h = 0;
    for (int i = 0; i < n; i++) h = (h * 31 + b[i]) % 1000003;
    return h % 4096;
}
/* of signed bytes: negative bytes can make it negative */
static int hash_signed(const signed char *b, int n) {
    int h = 0;
    for (int i = 0; i < n; i++) h = (h * 31 + b[i]) % 1000003;
    return h % 4096;
}
/* of 16-bit values, either kind */
static int hash_shorts(const unsigned short *u, const short *s, int n) {
    int h = 0, g = 0;
    for (int i = 0; i < n; i++) {
        h = (h * 7 + u[i]) % 65521;
        g = (g * 7 + s[i]) % 65521;
    }
    return h * 3 + g;
}
/* starting outside the range, or below 0 */
static int from(int start, const unsigned char *b, int n) {
    int h = start;
    for (int i = 0; i < n; i++) h = (h * 3 + b[i]) % 101;
    return h;
}
/* set in two places, and only in some rounds */
static int twice(const unsigned char *b, int n) {
    int h = 5;
    for (int i = 0; i < n; i++) {
        if (b[i] % 3 == 0) h = (h + b[i]) % 977;
        else if (b[i] % 3 == 1) h = (h * 2 + 1) % 977;
    }
    return h % 64;
}
/* a mask: 0 to the mask, whatever is masked */
static int masked(const int *a, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s = (s + (a[i] & 255)) % 1009;
    return s;
}

/* loops that run once: their body, with `break` and `continue` going where they would */
static int once(int x) {
    int s = 0, k;
    for (k = 0; k < 1; k++) {
        if (x > 5) continue;
        s += x * 3;
        if (x > 2) break;
        s += 100;
    }
    for (int j = 7; j < 8; j++) s += j * x;
    return s * 10 + k;
}

int main(void) {
    unsigned char b[300];
    signed char sb[300];
    unsigned short u[200];
    short s[200];
    int a[100];
    for (int i = 0; i < 300; i++) {
        b[i] = next(256);
        sb[i] = next(256) - 128;
    }
    for (int i = 0; i < 200; i++) {
        u[i] = next(65536);
        s[i] = next(65536) - 32768;
    }
    for (int i = 0; i < 100; i++) a[i] = next(2000000) - 1000000;
    printf("%d %d %d\n", hash_bytes(b, 300), hash_bytes(b, 0), hash_signed(sb, 300));
    printf("%d\n", hash_shorts(u, s, 200));
    printf("%d %d %d %d\n", from(0, b, 50), from(100, b, 50), from(5000, b, 50), from(-77, b, 50));
    printf("%d %d %d\n", from(-77, b, 0), twice(b, 300), masked(a, 100));
    printf("%d %d %d\n", once(1), once(4), once(9));
    return 0;
}
