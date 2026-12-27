#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int len(const char *s) { int n = 0; for (; *s; s++) n += (*s & 0xC0) != 0x80; return n; }
static const char *at(const char *s, int i) { while (i-- > 0) { s++; while ((*s & 0xC0) == 0x80) s++; } return s; }
static int code(const char *p) {
    const unsigned char *s = (const unsigned char *)p;
    if (s[0] < 0x80) return s[0];
    if (s[0] < 0xE0) return (s[0] & 31) << 6 | (s[1] & 63);
    if (s[0] < 0xF0) return (s[0] & 15) << 12 | (s[1] & 63) << 6 | (s[2] & 63);
    return (s[0] & 7) << 18 | (s[1] & 63) << 12 | (s[2] & 63) << 6 | (s[3] & 63);
}
static int get(const char *s, int i) { return code(at(s, i < 0 ? i + len(s) : i)); }
static char *shown(const char *s) {
    static char out[8][64]; static int k; char *o = out[k++ % 8];
    int n = len(s);
    sprintf(o, "%d %d %d", n, n ? get(s, n - 1) : 0, n ? get(s, n / 2) : 0);
    return o;
}
static char *times(const char *s, int n) { char *r = calloc(1, strlen(s) * n + 1); while (n-- > 0) strcat(r, s); return r; }
static char *join(const char *a, const char *b) { char *r = malloc(strlen(a) + strlen(b) + 1); strcpy(r, a); strcat(r, b); return r; }
static char *replace(const char *s, const char *a, const char *b) {
    char *r = calloc(1, strlen(s) * 4 + 1), *o = r;
    while (*s) if (!strncmp(s, a, strlen(a))) { strcpy(o, b); o += strlen(b); s += strlen(a); } else *o++ = *s++;
    return r;
}
static int count(const char *s, const char *a) { int n = 0; while ((s = strstr(s, a))) { n++; s += strlen(a); } return n; }

int main(void) {
    for (int n = 0; n < 70; n++) {
        char *a = join(times("x", n), "é"), *b = join("日", times("y", n)), *c = join(a, b);
        printf("%d %s %s %s %d ", n, shown(a), shown(b), shown(c), n + 1);
        const char *p = at(c, n), *q = at(c, n + 2);
        printf("%.*s\n", (int)(q - p), p);
    }
    char *s = calloc(1, 10000);
    for (int i = 0; i < 3000; i++) { strcat(s, i % 97 == 50 ? "ß" : "ab"); if (i % 500 == 0) printf("%d %s\n", i, shown(s)); }
    printf("%s %d %d %d\n", shown(s), get(s, 100), get(s, 2000), get(s, 99));
    char *t = calloc(1, 10000), num[16]; strcpy(t, "€");
    for (int i = 0; i < 300; i++) { sprintf(num, "%d,", i); strcat(t, num); strcat(t, i % 2 == 0 ? "z" : "ñ"); }
    printf("%s %s\n", shown(t), at(t, len(t) - 20));
    int total = 0;
    for (int round = 0; round < 50; round++) {
        char line[400] = "";
        for (int i = 0; i < round; i++) { strcat(line, round % 3 == 0 ? "ü" : "u"); strcat(line, "-"); }
        total += len(line);
        if (round % 10 == 9) printf("%d %s\n", round, shown(line));
    }
    printf("%d\n", total);
    const char *just = "0123456789012345678901234567890123456789012345678901234567é";
    const char *l = "à la carte, à la mode, à la folie, à la rigueur, à la française, à la minute, voilà";
    printf("%s %s %s %d\n", shown("naïve"), shown(just), shown(l), count(l, "à"));
    for (int i = 0; i < 5; i++) printf("%d %d\n", get(l, i * 17), get(l, -1 - i * 9));
    printf("%s %s false true\n", shown(join(l, "!")), shown(l));
    const char *up = "À LA CARTE, À LA MODE, À LA FOLIE, À LA RIGUEUR, À LA FRANÇAISE, À LA MINUTE, VOILÀ";
    printf("%s %d %s %s\n", up, len(up), shown(replace(l, "à", "a")), shown(replace(l, "a", "é")));
    printf("%d %s %s\n", count(l, " ") + 1, shown(replace(l, " ", "·")), shown(times("à", 40)));
    return 0;
}
