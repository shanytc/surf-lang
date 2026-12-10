/* Places in the frame no pointer reaches (see private_places.sf) */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <ctype.h>

struct Spare { int *at; };

int total(int *a, int n) {
    struct Spare spare = { malloc(n * sizeof(int)) };
    int sum = 0;
    for (int r = 0; r < 3; r++) {
        for (int i = 0; i < n; i++) spare.at[i] = a[i] * (r + 1);
        for (int i = 0; i < n; i++) sum += spare.at[n - 1 - i] * (i + 1);
    }
    printf("freed\n");
    free(spare.at);
    return sum;
}

struct Pair { int a; int b; };

struct Pair *watched;

int peek(void) {
    if (watched == NULL) return -1;
    return watched->a * 10 + watched->b;
}

int noise(int x) {
    printf("noise %d\n", x);
    return x * 2;
}

int pairs(int k) {
    struct Pair p = {0, 0};
    int m = noise(k);
    p.a = m;
    p.b = m + 1;
    struct Pair q = {0, 0};
    watched = &q;
    q.a = 3;
    int r = peek();
    q.a = 4;
    q.b = 5;
    r = r * 100 + peek();
    watched = NULL;
    return p.a + p.b + r + peek();
}

int flags(int n) {
    int found = 1;
    int keep = 7;
    for (int i = 0; i < n; i++) {
        if (i * i == 49) found = 0;
    }
    int j = 0;
    while (j < n) {
        j += 3;
        if (j > 10) break;
    }
    int seen = 0;
    for (int i = 0; i < 4; i++) {
        for (int k = 0; k < i; k++) seen += keep;
        keep = keep + 1;
    }
    return found * 100000 + keep * 1000 + seen * 10 + j;
}

int main(void) {
    int a[5] = {1, 2, 3, 4, 5};
    printf("%d\n", total(a, 5));
    printf("%d\n", pairs(3));
    printf("%d %d\n", flags(5), flags(20));
    for (int c = 0; c < 3; c++) putchar('a' + c);
    putchar('\n');
    int big = 1000000;
    int wrapped = big * big;
    printf("%d %d %c %c\n", abs(-7), abs(3 - 10), toupper('q'), tolower('Q'));
    printf("%d\n", abs(wrapped));
    unsigned char buf[8];
    memset(buf, -1, 4);
    memset(&buf[4], 'z', 3);
    buf[7] = 0;
    printf("%d %d %s\n", buf[0], buf[3], (char *)&buf[4]);
    return 0;
}
