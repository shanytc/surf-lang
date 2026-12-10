/* Values only ever read as their lowest byte (see byte_values.sf) */
#include <stdio.h>

unsigned seed = 99;
static int next(int n) {
    seed = seed * 1103515245u + 12345u;
    return (int)((seed >> 16) % (unsigned)n);
}

/* a character picked in branches, numbers past 127 and below 0 among them */
static unsigned char pick(int s, int k) {
    unsigned char c = '.';
    if (s == 0) c = 'F';
    else if (s == 1 && k > 3) c = 200;
    else if (s == 1) c = (unsigned char)(-56);
    else if (s == 2) c = (unsigned char)('0' + k);
    else if (s == 3) c = (unsigned char)(k * 37 + 250);
    else if (s == 4 && k == 0) c = 0;
    return c;
}

int main(void) {
    unsigned char line[64];
    int n = 0;
    for (int i = 0; i < 30; i++) {
        int s = next(6), k = next(12);
        unsigned char c = 'x';
        if (s == 0) c = 'F';
        else if (s == 1) c = 255;
        else if (s == 2) c = (unsigned char)('0' + k * 30);
        else if (s == 3) c = (unsigned char)(-1 - k);
        unsigned char d = c;
        line[n] = d;
        line[n + 1] = pick(s, k);
        n += 2;
    }
    int sum = 0;
    for (int i = 0; i < n; i++) sum = sum * 31 + line[i];
    printf("%d %d %d %d %d\n", sum, line[0], line[1], line[58], line[59]);
    for (int s = 0; s < 6; s++) printf("%d %d %d\n", pick(s, 0), pick(s, 5), pick(s, 11));
    return 0;
}
