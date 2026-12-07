#include <stdio.h>

static const int VALUES[18] = {0, 1, -1, 2, -2, 3, -3, 7, -7, 100, -100, 12345, -12345, 1000002, -1000004, 2147483647, -2147483647 - 1, -2147483647};

static int mix(int h, int v) { return (int)((unsigned)h * 31u + (unsigned)v); }
static int below(int x, int limit) { return x % limit; }
static int part(int x, int by) { return x / by; }
/* Surf's division: by -1 it negates, wrapping around */
static int quotient(int a, int b) { return b == -1 ? (int)(0u - (unsigned)a) : a / b; }
static int remainder_of(int a, int b) { return b == -1 ? 0 : a % b; }

int main(void) {
    int h = 0;
    for (int i = 0; i < 18; i++) {
        int v = VALUES[i];
        h = mix(h, v / 1);
        h = mix(h, v % 1);
        h = mix(h, v / 2);
        h = mix(h, v % 2);
        h = mix(h, v / 3);
        h = mix(h, v % 3);
        h = mix(h, v / 4);
        h = mix(h, v % 4);
        h = mix(h, v / 5);
        h = mix(h, v % 5);
        h = mix(h, v / 6);
        h = mix(h, v % 6);
        h = mix(h, v / 7);
        h = mix(h, v % 7);
        h = mix(h, v / 8);
        h = mix(h, v % 8);
        h = mix(h, v / 9);
        h = mix(h, v % 9);
        h = mix(h, v / 10);
        h = mix(h, v % 10);
        h = mix(h, v / 12);
        h = mix(h, v % 12);
        h = mix(h, v / 13);
        h = mix(h, v % 13);
        h = mix(h, v / 16);
        h = mix(h, v % 16);
        h = mix(h, v / 24);
        h = mix(h, v % 24);
        h = mix(h, v / 25);
        h = mix(h, v % 25);
        h = mix(h, v / 100);
        h = mix(h, v % 100);
        h = mix(h, v / 128);
        h = mix(h, v % 128);
        h = mix(h, v / 641);
        h = mix(h, v % 641);
        h = mix(h, v / 1000);
        h = mix(h, v % 1000);
        h = mix(h, v / 1024);
        h = mix(h, v % 1024);
        h = mix(h, v / 65537);
        h = mix(h, v % 65537);
        h = mix(h, v / 1000003);
        h = mix(h, v % 1000003);
        h = mix(h, v / 1073741824);
        h = mix(h, v % 1073741824);
        h = mix(h, v / 2147483647);
        h = mix(h, v % 2147483647);
        h = mix(h, v / (-2147483647 - 1));
        h = mix(h, v % (-2147483647 - 1));
        h = mix(h, quotient(v, -1));
        h = mix(h, remainder_of(v, -1));
        h = mix(h, v / (-2));
        h = mix(h, v % (-2));
        h = mix(h, v / (-3));
        h = mix(h, v % (-3));
        h = mix(h, v / (-7));
        h = mix(h, v % (-7));
        h = mix(h, v / (-16));
        h = mix(h, v % (-16));
        h = mix(h, v / (-1000));
        h = mix(h, v % (-1000));
        h = mix(h, v / (-65536));
        h = mix(h, v % (-65536));
    }
    printf("%d\n", h);
    printf("%d %d %d %d\n", VALUES[16] / 3, VALUES[16] % 7, VALUES[15] / (-16), VALUES[2] % 1024);
    int s = 0;
    for (int i = 0; i < 5000; i++) s = mix(s, i / 7 + i % 16 + i / 1000 + i % 13 + i / 64);
    printf("%d\n", s);
    int t = 0;
    for (int i = -3000; i < 3000; i += 7) t = mix(t, below(i, 24) + below(i, 12) * 3 + below(i, -5) + part(i, 10) + part(i, -8));
    printf("%d\n", t);
    return 0;
}
