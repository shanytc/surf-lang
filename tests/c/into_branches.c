#include <stdio.h>
/* goto into another branch */
static int one(const char *z) {
    int s = 0, neg = 0, state = 0; unsigned v;
    if ((v = (unsigned)z[0] - '0') < 10) {
    digits:
        state = 1; s = v; z++;
        while ((v = (unsigned)z[0] - '0') < 10) { s = s * 10 + v; z++; }
    } else if (z[0] == '-') {
        neg = 1; z++;
        if ((v = (unsigned)z[0] - '0') < 10) goto digits;
    } else if (z[0] == '+') {
        z++;
        if ((v = (unsigned)z[0] - '0') < 10) goto digits;
    } else {
        s = -7;
    }
    return (neg ? -s : s) * 10 + state;
}
static int two(const char *z) {
    int s = 0, state = 0; unsigned v;
again:
    if ((v = (unsigned)z[0] - '0') < 10) {
    digits:
        state = 1; s = v; z++;
        while ((v = (unsigned)z[0] - '0') < 10) { s = s * 10 + v; z++; }
    } else if (z[0] == '+') {
        z++;
        if ((v = (unsigned)z[0] - '0') < 10) goto digits;
    } else if (z[0] == ' ') {
        do { z++; } while (z[0] == ' ');
        goto again;
    }
    return s * 10 + state;
}
static int three(int k) {
    int n = 0;
    if (k == 1) goto in;
    for (n = 100; n < 103; n++) {
        if (k == 2) { in: n += 1000; k = 3; }
        n += k;
    }
    return n;
}
int main(void) {
    const char *t[] = {"12", "-34", "+56", "x", " 7", "  +8", "-", "+", ""};
    for (int i = 0; i < 9; i++) printf("%d %d\n", one(t[i]), two(t[i]));
    for (int i = 0; i < 4; i++) printf("%d\n", three(i));
    return 0;
}
