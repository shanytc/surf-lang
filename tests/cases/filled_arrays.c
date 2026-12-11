#include <stdio.h>
#include <string.h>

static void ints(const int *a, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf(i ? ", %d" : "%d", a[i]);
    printf("]");
}

int main(void) {
    int total = 0;
    for (int round = 0; round < 4; round++) {
        int a[6], z[5] = {0}, b[3] = {round + 1, 2, 3}, g[4] = {round, 9};
        for (int i = 0; i < 6; i++) a[i] = round;
        a[round] += 10;
        z[round] = round + 1;
        b[2] += a[round];
        g[3] = b[2];
        for (int i = 0; i < 6; i++) total = (total * 7 + a[i]) % 1000003;
        for (int i = 0; i < 5; i++) total = (total * 5 + z[i]) % 1000003;
        for (int i = 0; i < 3; i++) total = (total * 3 + b[i]) % 1000003;
        for (int i = 0; i < 4; i++) total = (total * 11 + g[i]) % 1000003;
        if (round == 2) {
            ints(a, 6);
            printf("\n");
            ints(z, 5);
            ints(b, 3);
            ints(g, 4);
            printf("\n");
        }
    }
    printf("%d\n", total);

    int c[4] = {1, 2, 3, 4};
    int r[4] = {c[3], c[2], c[1], c[0]};
    memcpy(c, r, sizeof c);
    ints(c, 4);
    printf("\n");
    int s = c[0] + c[1];
    for (int i = 0; i < 4; i++) c[i] = s;
    ints(c, 4);
    printf("\n");
    memset(c, 0, sizeof c);
    ints(c, 4);
    printf("true\n");

    unsigned char bytes[5];
    memset(bytes, 200, 5);
    bytes[4] = 7;
    printf("[%d, %d, %d, %d, %d]", bytes[0], bytes[1], bytes[2], bytes[3], bytes[4]);
    printf("[true, false, true]");
    printf("[%g, %g, %g]", 0.5, 0.5, 2.25);
    printf("[%g, %g]\n", 1.5, 2.5);
    printf("true\n");
    return 0;
}
