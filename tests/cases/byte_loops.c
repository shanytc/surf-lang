#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef unsigned char u8;

int prefix(u8 *a, u8 *b, int from, int n) {
    int i = from;
    while (i < n && a[i] == b[i]) i++;
    return i;
}

int eights(u8 *a, u8 *b, int n, int leave) {
    int i = prefix(a, b, 0, n);
    if (i == n) return 1000 + n;
    return i / 8 < n / 8 && !leave ? -1 : i;
}

int main() {
    u8 x[80], y[80];
    int sum = 0;
    for (int skip = 0; skip < 9; skip++) {
        for (int bad = 0; bad < 41; bad++) {
            for (int m = 0; m < 80; m++) { x[m] = (u8)(m * 7); y[m] = 0; }
            memcpy(y + skip, x, 60);
            y[bad + skip] = x[bad] ^ 128;
            y[bad + skip + 5] = 3;
            u8 *p = x, *q = y + skip;
            for (int n = 0; n < 48; n++) {
                int all = prefix(p, q, 0, n);
                sum = (sum * 31 + (all == n)) & 0xFFFFFF;
                sum = (sum * 31 + all) & 0xFFFFFF;
                sum = (sum * 31 + prefix(p, q, n / 3, n)) & 0xFFFFFF;
                sum = (sum * 31 + (all == n ? -1 : all * 2) + 1) & 0xFFFFFF;
                sum = (sum * 31 + eights(p, q, n, 0) + 1) & 0xFFFFFF;
                sum = (sum * 31 + eights(p, q, n, 1) + 1) & 0xFFFFFF;
            }
            printf("%d %d %d\n", skip, bad, sum);
        }
    }
    printf("%d\n", prefix(x, y, 5, -2147483647));

    u8 *big = malloc(30000), *other = malloc(30000);
    for (int m = 0; m < 30000; m++) big[m] = (u8)(m * 11 + (m >> 8));
    int bads[] = {4070, 4080, 4096, 4097, 8191, 9999, 12000};
    for (int start = 0; start < 34; start++) {
        for (int m = 0; m < 12001; m++) other[m + start * 3] = big[m + start];
        for (int k = 0; k < 7; k++) {
            int bad = bads[k];
            u8 *p = big + start, *q = other + start * 3;
            u8 was = q[bad];
            q[bad] = was ^ 1;
            sum = (sum * 31 + prefix(p, q, 0, 12000)) & 0xFFFFFF;
            sum = (sum * 31 + prefix(p, q, 13, bad)) & 0xFFFFFF;
            int all = prefix(p, q, 0, 11999);
            sum = (sum * 31 + (all == 11999 ? -1 : all * 2)) & 0xFFFFFF;
            sum = (sum * 31 + eights(p, q, 12000, 1)) & 0xFFFFFF;
            sum = (sum * 31 + eights(p, q, bad, 0)) & 0xFFFFFF;
            sum = (sum * 31 + (prefix(p, q, 0, bad + 1) == bad + 1 ? 5 : 3)) & 0xFFFFFF;
            q[bad] = was;
        }
        printf("%d %d\n", start, sum);
    }
    printf("true 1000\n");
}
