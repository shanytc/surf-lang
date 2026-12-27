#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
typedef uint64_t u64;
static u64 folded(const char *t) { u64 h = 7; for (; *t; t++) h = h * 31 + (unsigned char)*t; return h; }
static int part(int *a, int from, int to) { int h = 1; for (int i = from; i < to; i++) h = h * 31 + a[i]; return h; }
static int with_place(int *a, int from, int to) { int h = 1; for (int i = from; i < to; i++) h = h * 33 + a[i] * i; return h; }
static int until(int *a, int n) {
    int h = 0, i = 0;
    while (i < n) { h = h * 31 + a[i]; i++; }
    int m = n, k = 0;
    while (k < m) { h = h * 31 + a[k]; if (a[k] == 5) m--; k++; }
    return h * 100 + i * 10 + k;
}
static int chars(const char *t) { int n = 0; for (; *t; t++) n += (*t & 0xC0) != 0x80; return n; }
static void put(char *t, const char *p) { static char *of; static size_t at; if (of != t || !*t) { of = t; at = strlen(t); } strcpy(t + at, p); at += strlen(p); }
int main(void) {
    int numbers[40];
    for (int i = 0; i < 40; i++) numbers[i] = (i * 7919) % 101 - 50 + (i % 7 == 3 ? 5 - ((i * 7919) % 101 - 50) : 0);
    int *middle = &numbers[20];
    char text[20] = "";
    for (int n = 0; n < 13; n++) {
        printf("%d %llu %d %d %d %d %d %d\n", n, (unsigned long long)folded(text), part(middle, 0, n), part(middle, -n, n), part(middle, -n, -1), part(middle, n, 0), with_place(middle, -n, n), until(middle, n));
        text[n] = 97 + n; text[n + 1] = 0;
    }
    int fixed = 3;
    for (int i = 0; i < 19; i++) fixed = fixed * 31 + middle[i];
    printf("%d\n", fixed);
    char *built = calloc(1, 20000), *held = calloc(1, 20000), p[32];
    for (int i = 0; i < 5000; i++) { if (i % 1000 == 999) put(built, "\xC3\xA9"); else { p[0] = 97 + i % 26; p[1] = 0; put(built, p); } }
    printf("%d %llu\n", chars(built), (unsigned long long)folded(built));
    for (int i = 0; i < 5000; i++) { p[0] = 48 + i % 10; p[1] = 0; put(built, p); if (i == 2500) strcpy(held, built); }
    printf("%d %llu %d %llu\n", chars(built), (unsigned long long)folded(built), chars(held), (unsigned long long)folded(held));
    char *pieces = calloc(1, 1000000);
    const char *longer = "a piece of text that's longer than a short string holds, and one that isn't ASCII: \xC3\xBC";
    for (int i = 0; i < 3000; i++) {
        sprintf(p, "%d", i - 1500); put(pieces, p);
        put(pieces, ", ");
        if (i % 100 == 0) put(pieces, longer);
        if (i % 7 == 0) continue;
        for (int k = 0; k < i % 3; k++) { sprintf(p, "%d", k); put(pieces, p); sprintf(p, "%lld", (long long)i * 1000000007LL); put(pieces, p); }
        if (i == 2900) break;
        put(pieces, "\n");
    }
    printf("%d %llu\n", chars(pieces), (unsigned long long)folded(pieces));
    printf("0 []\n");
    return 0;
}
