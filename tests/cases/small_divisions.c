/* Divisions of small values by numbers (see small_divisions.sf) */
#include <stdio.h>

int hash(unsigned char *text, int n, int m) {
    int h = 0;
    for (int i = 0; i < n; i++) h = (h * 31 + text[i]) % m;
    return h;
}

int quotients(int m, int d) {
    int h = 0, s = 0;
    for (int i = 0; i < 3000; i++) {
        h = (h * 29 + i % 251) % m;
        s = s * 3 + (h * 31 + 255) / d + (h * 31 + 255) % d;
    }
    return s;
}

// (by numbers written in the code: the multiplication and shift take these)
int constants(unsigned char *text, int n) {
    int a = 0, b = 0, c = 0, s = 0;
    for (int i = 0; i < n; i++) {
        a = (a * 31 + text[i % 256]) % 1000003;
        b = (b * 31 + text[i % 256]) % 65537;
        c = (c * 31 + text[i % 256]) % 7;
        int x = a * 31 + 255;
        s = s * 5 + x / 1000003 + x / 7 + x % 12345 + x / 33554431 + b / 3 + c;
    }
    return s;
}

int main(void) {
    unsigned char text[256];
    for (int i = 0; i < 256; i++) text[i] = (i * 167 + 13) % 256;
    int primes[8] = {1000003, 65537, 3, 7, 1000, 10, 999983, 1048573};
    for (int k = 0; k < 8; k++) {
        printf("%d %d %d\n", hash(text, 256, primes[k]), hash(text, 17, primes[k]), quotients(primes[k], primes[(k + 3) % 8]));
    }
    // (the ends: 0, and the most such a value can be)
    int most = 1082401 * 31 + 255;
    int ds[6] = {3, 7, 1000003, 12345, 33554431, 2};
    for (int k = 0; k < 6; k++) {
        int d = ds[k];
        int h = 0, s = 0;
        for (int i = 0; i < 1000; i++) {
            h = (h + 1082401 - i % 2) % 1082402;
            int x = h * 31 + 255;
            s = s * 7 + x / d - x % d;
        }
        printf("%d %d %d\n", s, most / d, most % d);
    }
    printf("%d %d %d\n", constants(text, 5000), constants(text, 1), constants(text, 0));
    return 0;
}
