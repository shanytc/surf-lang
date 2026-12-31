// printf and its kin: every conversion, with every flag.
#include <math.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int say(const char *format, ...) {
    char line[200];
    va_list list;
    va_start(list, format);
    int n = vsnprintf(line, sizeof line, format, list);
    va_end(list);
    printf("[%s] %d\n", line, n);
    return n;
}
static double added(int n, ...) {
    va_list list, again;
    va_start(list, n);
    va_copy(again, list);
    double sum = 0;
    for (int i = 0; i < n; i++) sum += va_arg(list, double);
    for (int i = 0; i < n; i++) sum += va_arg(again, double);
    va_end(again);
    va_end(list);
    return sum;
}

int main(void) {
    say("%d|%5d|%-5d|%05d|%+d|% d|%.3d", 42, 42, 42, 42, 42, 42, 42);
    say("%d|%5d|%-5d|%05d|%+d|% d|%.3d", -42, -42, -42, -42, -42, -42, -42);
    say("%x|%X|%#x|%#o|%o|%08x|%#010x|%-#8x|", 255, 255, 255, 8, 8, 255, 255, 255);
    say("%.0d|%.0d|%5.0d|%#.0o|%#x", 0, 1, 0, 0, 0);
    say("%u|%hu|%hhu|%hd|%hhd", 4000000000u, 70000, 300, 70000, 200);
    say("%ld|%lu|%lld|%llu|%zu|%td|%jd", 1L, 2UL, -3LL, 18446744073709551615ULL, (size_t)5, (ptrdiff_t)-6, (intmax_t)7);
    say("%c%c|%3c|%-3c|%%", 'o', 'k', 'x', 'y');
    say("%s|%10s|%-10s|%.2s|%*s|%-*s|%.*s|", "text", "text", "text", "text", 6, "ab", 6, "cd", 1, "ef");
    say("%f|%.2f|%8.3f|%-8.3f|%08.3f|%+.1f|% .1f|%.0f|%#.0f", 3.14159, 3.14159, 3.14159, 3.14159, -3.14159, 2.0, 2.0, 2.5, 2.5);
    say("%e|%.2e|%E|%.0e|%12.3e", 12345.678, 12345.678, 0.00012, 5e10, 1e-300);
    say("%g|%g|%g|%g|%g|%G|%#g|%.3g", 100000.0, 1000000.0, 0.0001, 0.00001, 0.5, 1e-10, 1.5, 1234.5);
    say("%f|%5.1f|%-6f|%06f|%E|%g", INFINITY, -INFINITY, INFINITY, INFINITY, INFINITY, -INFINITY);
    say("%a|%A|%.2a|%a|%a", 1.0, 255.5, 3.14159, 0.0, -0.15625);
    say("%.20f|%.15g|%.17g", 0.1, 0.1, 0.1);
    say("%5d%%|%s", 50, "");
    printf("%*d|%-*d|%.*f\n", 5, 1, 5, 2, 2, 1.005);
    printf("%d %s %g {}\n", 1, "two", 3.5);
    printf("{%g: %d}\n", 0.25, 7);
    printf("%c %f\n", 'c', 1.5);
    char small[6];
    int n = snprintf(small, sizeof small, "%s", "too long for it");
    printf("%d '%s'\n", n, small);
    n = snprintf(NULL, 0, "%d-%d", 100, 2000);
    printf("%d\n", n);
    n = sprintf(small, "%.1f", 2.25);
    printf("%d %s\n", n, small);
    fprintf(stdout, "%5.2f %s\n", 1.0 / 3, "to stdout");
    n = printf("%g\n", 0.1 + 0.2);
    printf("%d\n", n);
    printf("%g\n", added(3, 1.5, 2.5, 4.0));
    char longer[600];
    memset(longer, 'x', 599);
    longer[599] = 0;
    n = printf("%s%.1f\n", longer, 1.0);
    printf("%d\n", n);
    int64_t i = -5;
    uint8_t byte = 200;
    float single = 1.1f;
    printf("%lld %d %f %.9g\n", (long long)i, byte, single, single);
    return 0;
}
