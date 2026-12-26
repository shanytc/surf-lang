#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* the character at `*p`, which moves past it */
static int next(const char **p) {
    const unsigned char *s = (const unsigned char *)*p;
    int c = s[0], n = 1;
    if (c >= 0xF0) { c = (c & 7) << 18 | (s[1] & 63) << 12 | (s[2] & 63) << 6 | (s[3] & 63); n = 4; }
    else if (c >= 0xE0) { c = (c & 15) << 12 | (s[1] & 63) << 6 | (s[2] & 63); n = 3; }
    else if (c >= 0xC0) { c = (c & 31) << 6 | (s[1] & 63); n = 2; }
    *p += n;
    return c;
}

static char *made(int n) {
    char *s = calloc(n * 4 + 1, 1);
    for (int i = 0; i < n; i++) strcat(s, i % 3 == 0 ? "é" : i % 3 == 1 ? "z" : "😀");
    return s;
}

static int count(const char *s, int wanted) {
    int n = 0;
    while (*s) if (next(&s) == wanted) n++;
    return n;
}

static int first_digit(const char *s) {
    for (int i = 0; *s; i++) { int c = next(&s); if (c >= '0' && c <= '9') return i; }
    return -1;
}

int main(void) {
    const char *texts[] = {"", "a", "Tun", "é", "aé", "é1", "€uro 5", "😀", "x😀y", "seven b", "a longer text, of plain letters 7", "ünï çödé — 日本語 9 😀!"};
    for (int t = 0; t < 12; t++) {
        unsigned sum = 0;
        int n = 0;
        for (const char *p = texts[t]; *p; n++) sum = sum * 31 + next(&p);
        printf("%d %d %d\n", n, (int)sum, first_digit(texts[t]));
    }

    printf("%s%s\n", "abcabc", "a-b-c-");
    char *more = made(7);
    printf("a-b-c-%s\n", more);
    free(more);
    char *many = made(1000);
    printf("%d %d %d\n", count(many, 0xE9), count(many, 0x1F600), count(many, 'q'));
    free(many);

    const char *word = "añb€c";
    for (const char *p = word; *p;) {
        int a = next(&p), i = 0;
        if (a == 'b') continue;
        for (const char *q = word; *q; i++) if (next(&q) == a) { printf("%d ", i); break; }
    }
    printf("\n");
    int i = 0;
    for (const char *p = word; *p; i++) {
        int c = next(&p);
        if (i % 2 == 1) continue;
        printf("%d:%d ", i, c);
    }
    printf("\n");
    return 0;
}
