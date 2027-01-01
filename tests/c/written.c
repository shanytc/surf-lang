// sprintf and snprintf with a format known beforehand: every conversion with every flag, too little room, and values that are
// what's written over.
#include <limits.h>
#include <math.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static char line[400];
static int n;
#define SAY(...) (n = sprintf(line, __VA_ARGS__), printf("[%s] %d\n", line, n), n = snprintf(line, 9, __VA_ARGS__), printf("[%s] %d\n", line, n))

static int calls;
static int next(int by) { calls += by; return calls; }

// (numbers of 64 bits and floats in one function with what a call keeps: each has a place of its own)
static void chosen(double x, int width, int precision) {
    SAY("%.*g|%*.*f|%-*.*e|", precision, x, width, precision, x, width, precision, x);
    SAY("%*lld|%.*llu|%.*s", width, (long long)(x * 1e15), precision, (unsigned long long)x, precision, "abcdef");
}

int main(void) {
    SAY("nothing");
    SAY("");
    SAY("%%");
    SAY("100%% of %d%%", 7);
    SAY("\n%d\n\n%d\t\\\"%s\x01\x7f\xe9 \xc3\xa9\n", 7, 8, "\n\xc3\xa9\xff");
    int numbers[] = {0, 1, -1, 9, 10, 42, -42, 99, 100, 999, 1000, 12345, 1234567, 12345678, 99999999, 100000000, 123456789, INT_MAX, INT_MIN};
    for (int i = 0; i < (int)(sizeof numbers / sizeof *numbers); i++) {
        int x = numbers[i];
        SAY("%d", x);
        SAY("%d,%i;%u", x, x + 1u == 0 ? 0 : x, (unsigned)x);
        SAY("%5d|%-5d|%05d|%+d|% d|%.3d", x, x, x, x, x, x);
        SAY("%x|%X|%#x|%#o|%o|%08x|%#010x|%-#8x|", x, x, x, x, x, x, x, x);
        SAY("%hd|%hhd|%hu|%hhu|%hx", x, x, x, x, x);
        SAY("%.0d|%5.0d|%#.0o|%+.0d", x, x, x, x);
        SAY("%*d|%-*d|%.*d|%*.*d", 6, x, 6, x, 4, x, -8, 3, x);
    }
    long long wide[] = {0, -1, 9999999999999999ll, 10000000000000000ll, 1234567890123ll, -99999999, LLONG_MAX, LLONG_MIN};
    for (int i = 0; i < (int)(sizeof wide / sizeof *wide); i++) {
        long long x = wide[i];
        SAY("%lld %llu", x, (unsigned long long)x);
        SAY("%llx|%#llo|%022lld|%-22lld|", x, x, x, x);
        SAY("%zu|%td|%jd", (size_t)x, (ptrdiff_t)x, (intmax_t)x);
    }
    SAY("%ld|%lu", 123456L, 4000000000UL);
    SAY("%c%c|%3c|%-3c|", 'o', 'k', 'x', 'y');
    SAY("%s|%10s|%-10s|%.2s|%*s|%-*s|%.*s|", "text", "text", "text", "text", 6, "ab", 6, "cd", 1, "ef");
    SAY("%s%s%s", "", "a", "");
    SAY("%f|%.2f|%8.3f|%-8.3f|%08.3f|%+.1f|% .1f|%.0f|%#.0f", 3.14159, 3.14159, 3.14159, 3.14159, -3.14159, 2.0, 2.0, 2.5, 2.5);
    SAY("%e|%.2e|%E|%.0e|%12.3e", 12345.678, 12345.678, 0.00012, 5e10, 1e-300);
    SAY("%g|%g|%g|%g|%g|%G|%#g|%.3g", 100000.0, 1000000.0, 0.0001, 0.00001, 0.5, 1e-10, 1.5, 1234.5);
    SAY("%f|%5.1f|%-6f|%06f|%E|%g", INFINITY, -INFINITY, INFINITY, INFINITY, INFINITY, -INFINITY);
    SAY("%.17g|%*.*f|%lf", 0.1, 9, 2, 1.005, 0.5f);
    for (int i = 0; i < 6; i++) chosen(0.5 + i * 1.25, 4 * i - 9, i);

    // what's written over is read first
    char text[32] = "abcdef";
    sprintf(text, "%c%c%c-%d", text[2], text[1], text[0], text[3]);
    printf("%s\n", text);
    // what's given is worked out once
    char *at = text;
    at += sprintf(at, "%d", next(1));
    at += sprintf(at, ",%d", next(2));
    at += sprintf(at, "%s", ";");
    sprintf(at++, "%d%d", next(3) > 5, 7);
    printf("%s %d %d\n", text, (int)(at - text), calls);
    // nothing past the text is touched
    char exact[12];
    memset(exact, '#', sizeof exact);
    sprintf(exact, "%d", 1234567);
    for (int i = 0; i < 12; i++) printf("%d ", exact[i]);
    memset(exact, '#', sizeof exact);
    sprintf(exact, "%d%s", 12, "ab");
    for (int i = 0; i < 12; i++) printf("%d ", exact[i]);
    memset(exact, '#', sizeof exact);
    snprintf(exact, 6, "%d", 123456789);
    for (int i = 0; i < 12; i++) printf("%d ", exact[i]);
    snprintf(exact, 1, "%d", 5);
    printf("\n%d %d %d\n", exact[0], snprintf(exact + 1, 0, "%s-%d", "none", 100), exact[1]);
    printf("%d\n", snprintf(NULL, 0, "%d-%d", 100, 2000));
    const char *none = numbers[0] ? "" : 0;
    sprintf(text, "%s", none);
    printf("%s\n", text);
    return 0;
}
