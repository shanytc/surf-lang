#include <stdio.h>
#include <string.h>

typedef struct { int n; long long w; } P;

/* how many characters are in UTF-8 text */
static int length(const char *s) {
    int n = 0;
    for (; *s; s++) n += (*s & 0xC0) != 0x80;
    return n;
}

static void name(char *out, int depth) {
    char inner[32];
    if (depth == 0) { strcpy(out, "."); return; }
    name(inner, depth - 1);
    sprintf(out, "%d%d", depth, length(inner));
}

int main(void) {
    long long least = -9223372036854775807LL - 1;
    unsigned long long most = 18446744073709551615ULL;
    char s[256], t[64], again[256] = "", fourth[128] = "";
    printf("%lld%llu%lld%llu\n", least, most, least, most);
    printf("%d %d%d %d%d\n", -2147483647 - 1, 0, -1, 99999999, 100000000);
    printf("x\xC3\xA9x\xC3\xA9%d\xC3\xA9%d%d\n", length("\xC3\xA9\xC3\xA9\xC3\xA9\xC3\xA9\xC3\xA9x"), 7, length("\xC3\xA9" "12345678"));
    P p = {42, 1234567890123LL};
    printf("%d:%lld %d%% \"%d\"\n", p.n, p.w, p.n + 1, p.n);
    long long w = 1;
    int bytes = 0;
    for (int i = 0; i < 19; i++) {
        sprintf(s, "id%lld", w);
        printf("%s %d\n", s, length(s));
        bytes += length(s);
        sprintf(s, "seven b%lldeighteen or more bytes of text here%d", w, i);
        printf("%s %d\n", s, length(s));
        bytes += length(s);
        if (i == 1) strcpy(fourth, s);
        w *= 10;
    }
    printf("%d\n", bytes);
    sprintf(s, "%d%d", p.n, p.n);
    printf("%d-", length(s));
    name(t, 3);
    printf("%d-", length(t));
    name(t, 2);
    printf("%d\n", length(t));
    for (int i = 0; i < 5; i++) sprintf(again + strlen(again), "%d,%lld", i, p.w);
    sprintf(s, "seven b%lldeighteen or more bytes of text here%d", 10LL, 1);
    printf("%s %s %s\n", again, strcmp(fourth, s) == 0 ? "true" : "false", "true");
    printf("%u%d%d %5d|%14lld|\n", 200u, -100, 200 * 300, p.n, p.w);
    return 0;
}
