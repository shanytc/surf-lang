#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int calls = 0;

static int count(void) {
    calls += 1;
    return calls;
}

static int mix(int a, int b, int c, int d, int e, int f) {
    int total = 0;
    for (int i = 0; i < 4; i++) {
        total = total + a * i - b + c * d - e + f;
        total ^= i;
    }
    return total;
}

static int scale(int a, int b, int c, int d, int e, int f, int g) {
    int t = a + b + c + d + e + f;
    for (int i = 0; i < 10; i++) t += g * i - f;
    return t;
}

static int depth(int n, int acc) {
    int here = n * 3 + acc;
    int other = here - n;
    if (n == 0) return here + other;
    int below = depth(n - 1, acc + n);
    return below + here - other + n;
}

static int shifted(int a, int n) {
    int up = a << n;
    int down = (a * 1000) >> n;
    return up + down + a + n;
}
static int twice(int n) { return n * 2; }
static void bump(int *p) { *p = *p + 100; }

int main(void) {
    int a = 1, b = 2, c = 3, d = 4, e = 5, f = 6, g = 7, h = 8, k = 9;
    for (int round = 0; round < 5; round++) {
        a += b;
        b += c;
        c += d;
        d += e;
        e += f;
        f += g;
        g += h;
        h += k;
        k += round;
        a = a - count();
        b = count() + b;
        c = c ^ (d & 255);
        d = d | (e & 7);
    }
    printf("%d %d %d %d %d %d %d %d %d %d\n", a, b, c, d, e, f, g, h, k, calls);
    printf("%d %d %d %d\n", mix(1, 2, 3, 4, 5, 6), mix(-7, 8, -9, 10, -11, 12), depth(6, 1), scale(1, 2, 3, 4, 5, 6, 7));

    unsigned char small = 250;
    int letter = 'a';
    const char *text = "registers";
    int numbers[] = {3, 1, 4, 1, 5, 9, 2, 6};
    int *p = numbers;
    int sum = 0;
    for (int i = 0; i < 8; i++) {
        small += 3;
        letter = letter + 1;
        sum += *(p + i) * i;
        sum = sum - small;
    }
    printf("%d %c %d %s\n", small, letter, sum, text);
    if (small < 100 && small != 0) printf("%d %s %s\n", twice(small), truth(small > 20), truth(small == 18));
    signed char tiny = -5;
    signed char *tp = &tiny;
    *tp = 7;
    printf("%d %s %s\n", twice(tiny), truth(tiny > 3), truth(tiny == 7));
    printf("%d %d %d\n", shifted(3, 4), shifted(-5, 2), shifted(1, 0));

    int kept = 5;
    int uses = 0;
    for (int i = 0; i < 3; i++) {
        bump(&kept);
        uses += kept;
        kept += i;
    }
    printf("%d %d\n", kept, uses);

    int lo = 3, hi = 9, inside = 0;
    for (int i = 0; i < 12; i++) {
        if (i >= lo && i < hi) inside += 1;
        if (5 < i || i == lo) inside += 10;
        if (hi > i && !(i <= lo)) inside += 100;
    }
    printf("%d\n", inside);
    return 0;
}
