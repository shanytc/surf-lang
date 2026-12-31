// goto, switch, break and continue, wherever C lets them be.
#include <stdio.h>

static int kind(int n) {
    switch (n) {
    case 0: return 1;
    case 1:
    case 2: n += 10;
    case 3: n += 100; break;
    default: n = -n; break;
    case 1000: return 5;
    case 'a' ... 'f': return 6;
    case -5: { int k = n * 2; return k; }
    }
    return n;
}
static int duff(const char *from, char *to, int count) {
    int rounds = (count + 7) / 8, steps = 0;
    switch (count % 8) {
    case 0: do { *to++ = *from++; steps++;
    case 7:      *to++ = *from++; steps++;
    case 6:      *to++ = *from++; steps++;
    case 5:      *to++ = *from++; steps++;
    case 4:      *to++ = *from++; steps++;
    case 3:      *to++ = *from++; steps++;
    case 2:      *to++ = *from++; steps++;
    case 1:      *to++ = *from++; steps++;
            } while (--rounds > 0);
    }
    *to = 0;
    return steps;
}
static int find(int m[3][3], int what) {
    int i, j;
    for (i = 0; i < 3; i++)
        for (j = 0; j < 3; j++)
            if (m[i][j] == what) goto found;
    return -1;
found:
    return i * 10 + j;
}
static int cleanup(int fail) {
    int done = 0;
    if (fail == 1) goto one;
    done += 100;
    if (fail == 2) goto two;
    done += 1000;
    goto out;
two:
    done += 20;
one:
    done += 1;
out:
    return done;
}
static int crossing(int n) {
    int steps = 0;
    if (n & 1) goto middle;
top:
    steps += 1;
    if (steps > 50) return steps;
middle:
    steps += 10;
    if (n-- > 0) goto top;
    return steps;
}
static int machine(const char *s) {
    int count = 0;
start:
    switch (*s) {
    case 0: goto end;
    case ' ': s++; goto start;
    default: count++; goto word;
    }
word:
    if (*s && *s != ' ') { s++; goto word; }
    goto start;
end:
    return count;
}

int main(void) {
    for (int i = 0; i < 5; i++) printf("%d ", kind(i));
    printf("%d %d %d %d\n", kind(1000), kind('c'), kind(-5), kind('g'));
    char to[32];
    int steps = duff("hello, duff's device!", to, 21);
    printf("%d %s\n", steps, to);
    int m[3][3] = {{1, 2, 3}, {4, 5, 6}, {7, 8, 9}};
    printf("%d %d\n", find(m, 6), find(m, 10));
    printf("%d %d %d\n", cleanup(0), cleanup(1), cleanup(2));
    printf("%d %d\n", crossing(4), crossing(3));
    printf("%d\n", machine("  the quick  brown fox "));
    int n = 0;
    do {
        if (n == 3) continue;
        if (n == 7) break;
        printf("%d", n);
    } while (n++ < 10);
    puts("");
    for (int i = 0;; i++) {
        switch (i) {
        case 1: continue;
        case 4: goto over;
        default: break;
        }
        printf("[%d]", i);
    }
over:
    puts("");
    for (int i = 0, j = 10; i < j; i++, j--)
        if (i + j != 10) puts("wrong");
    while (1) {
        while (1) break;
        break;
    }
    unsigned long long x = 0x8000000000000000ull;
    switch (x) {
    case 0x8000000000000000ull: puts("big"); break;
    default: puts("no");
    }
    return 0;
}
